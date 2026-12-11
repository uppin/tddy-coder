{
  description = "tddy-coder development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay.url = "github:oxalica/rust-overlay";
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rustfmt" "clippy" "llvm-tools-preview" ];
        };
        # Buildroot 2024.02.6 (LTS) — not in nixpkgs; fetched from buildroot.org.
        # BUILDROOT_DIR is exported in shellHook so the VM image build daemon can find it.
        buildrootSrc = pkgs.fetchzip {
          name = "buildroot-2024.02.6-src";
          url = "https://buildroot.org/downloads/buildroot-2024.02.6.tar.gz";
          sha256 = "1hkr8vh670wiiw97ikh7damb1qymbzhha4cdgy1idzf86v1vqf3y";
        };
        # The C compiler the dev shell hands to `cc-rs` on macOS, for Objective-C only.
        #
        # nixpkgs' apple-sdk 14.4 headers use `uuid_string_t` (`usr/include/hfs/hfs_format.h`, reached
        # by `<CoreServices/CoreServices.h>`) without declaring it, so any C/Objective-C source that
        # imports Cocoa fails to compile. The `CXXFLAGS` workaround in the shellHook covers C++ only,
        # and a global `CFLAGS` carrying the same `-include` cannot stand in for it: cc-rs passes
        # `CFLAGS` to every file, assembly included, and `ring`'s `.S` files do not survive a C header.
        # So the header is forced in here, for `.m` / `.mm` sources only, and everything else goes to
        # the dev shell's own clang untouched. First needed by `mac-notification-sys`
        # (`tauri-plugin-notification`, Tddy Desktop's native notifications).
        #
        # Deliberately the nix clang, never Xcode's `/usr/bin/clang`: the SDK and the toolchain must
        # agree, and the shell's `DEVELOPER_DIR` points `/usr/bin/clang` at the nix SDK anyway.
        objcCc = pkgs.writeShellScriptBin "tddy-objc-cc" ''
          for arg in "$@"; do
            case "$arg" in
              *.m|*.mm) exec ${pkgs.stdenv.cc}/bin/clang -include "$SDKROOT/usr/include/uuid/uuid.h" "$@" ;;
            esac
          done
          exec ${pkgs.stdenv.cc}/bin/clang "$@"
        '';
      in
      {
        devShells.default = pkgs.mkShell ({
          nativeBuildInputs = [
            pkgs.pkg-config
          ] ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
            # libspa-sys uses bindgen; point at Nix libclang (avoid broken /usr/lib/llvm-* in pure shells)
            pkgs.clang
          ];
          buildInputs = [
            pkgs.glib
            pkgs.fontconfig
          ] ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
            # libstdc++.so.6 for prebuilt Node native addons and bindgen/libclang if host LLVM is probed.
            pkgs.stdenv.cc.cc.lib
            pkgs.libva
            # tddy-livekit-screen-capture → xcap → wayland-sys / gbm / drm (pkg-config)
            pkgs.wayland
            pkgs.wayland-protocols
            pkgs.libdrm
            pkgs.pipewire
            # khronos-egl (gbm / GPU capture path) needs egl.pc (libglvnd.dev on current nixpkgs)
            pkgs.libglvnd.dev
            # xcap → gbm-sys / X11 path: link needs libgbm and libxcb (-lgbm -lxcb)
            pkgs.libgbm
            pkgs.libxcb
            # Tauri (packages/tddy-desktop/src-tauri) → wry/tao on Linux: WebKitGTK 4.1 plus the
            # GTK stack it links against. macOS needs none of this — the webview is the system
            # WKWebView. Without these, `cargo build --workspace` fails on Linux at pkg-config.
            pkgs.webkitgtk_4_1
            pkgs.libsoup_3
            pkgs.gtk3
            # TLS for the webview's own network stack (glib-networking provides the GIO TLS backend)
            pkgs.glib-networking
            # Tauri renders the tray/window icons through librsvg
            pkgs.librsvg
            pkgs.cairo
            pkgs.pango
            pkgs.gdk-pixbuf
            pkgs.atk
          ];
          packages = [
            rustToolchain
            pkgs.rust-analyzer
            # Test runner used by CI (.github/workflows/ci.yml) and available
            # locally so a CI failure can be reproduced with the same command.
            pkgs.cargo-nextest
            pkgs.buf
            pkgs.protobuf
            # `cargo tauri dev` / `cargo tauri build` for packages/tddy-desktop.
            pkgs.cargo-tauri
            pkgs.bzip2
            pkgs.git
            # `tddy-tool-engine`'s Grep spawns `rg` (src/lib.rs `tool_grep`, src/shell.rs
            # `remote_tool_grep`), and the sandbox recipes grant the jail access to it. Until it
            # was declared here it was only ever present by accident of a developer's Homebrew, so
            # Grep failed with `spawn failed: No such file or directory` anywhere built from this
            # flake alone — including CI, where nothing had exercised the tool to notice.
            pkgs.ripgrep
            # The tmux session tabs (`#session-tabs` 3/7, 7/7) attach to and start tmux sessions,
            # and their daemon acceptance tests drive a real tmux on a private socket — declared so
            # CI has it rather than relying on one that happens to be on a developer's PATH.
            pkgs.tmux
            # A Coder workspace's (and a macOS host's) login shell: the target back-channel suite
            # (`tddy-agent-launch` tests/target_back_channel_shell_acceptance.rs) runs a child's
            # report command under zsh, which runs a pipeline's last element in the current shell.
            pkgs.zsh
            pkgs.bun
            # The snapshot publisher's decision script (scripts/snapshot-release.ts) shells
            # out to `gh` from inside this shell; without it the publish dies at `decide`.
            pkgs.gh
            pkgs.nodejs_20
            pkgs.util-linux
            pkgs.cmake
            pkgs.gnumake
            pkgs.qemu
            pkgs.xorriso
            pkgs.openssh
            # CI's snapshot packaging (#snapshot 3/4) rewrites the ELF interpreter and RPATH of the
            # release binaries with patchelf, and package-deb.sh builds the .deb with dpkg-deb —
            # both declared here so the same commands run locally (package-deb.test.ts) and in CI.
            pkgs.patchelf
            pkgs.dpkg
          ];
          shellHook = ''
            echo "tddy-coder dev shell: rustc, cargo, rustfmt, clippy, rust-analyzer, bun, node, rg"
            export BUILDROOT_DIR="${buildrootSrc}"

            # The `llvm-tools-preview` extension above ships llvm-cov / llvm-profdata
            # inside the toolchain's rustlib tree, which is NOT on PATH by default.
            # `tddy-tools analyze coverage` resolves both by name, so export the dir.
            if _tddy_llvm_bin="$(rustc --print target-libdir 2>/dev/null)"; then
              _tddy_llvm_bin="''${_tddy_llvm_bin%/lib}/bin"
              if [[ -x "$_tddy_llvm_bin/llvm-profdata" ]]; then
                export PATH="$_tddy_llvm_bin:$PATH"
              fi
            fi
          '' + pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
            export LIBCLANG_PATH="${pkgs.llvmPackages.libclang.lib}/lib"
          '' + ''
            if _tddy_root="$(git rev-parse --show-toplevel 2>/dev/null)"; then
              if [[ -d "$_tddy_root/node_modules/.bin" ]]; then
                export PATH="$_tddy_root/node_modules/.bin:$PATH"
              fi
              if [[ -f "$_tddy_root/scripts/ssh-exec-test-fixture.sh" ]]; then
                source "$_tddy_root/scripts/ssh-exec-test-fixture.sh"
              fi
            fi
          '' + pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isDarwin ''
            export CXXFLAGS="-include ''${SDKROOT}/usr/include/uuid/uuid.h''${CXXFLAGS:+ $CXXFLAGS}"
            # Objective-C sources only — see `objcCc` above. cc-rs reads the compiler per target.
            export CC_aarch64_apple_darwin="${objcCc}/bin/tddy-objc-cc"
            export CC_x86_64_apple_darwin="${objcCc}/bin/tddy-objc-cc"
          '';
        } // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        });
      }
    );
}
