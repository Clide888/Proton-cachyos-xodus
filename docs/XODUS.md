# Xodus Integration

This fork combines [Proton-CachyOS](https://github.com/CachyOS/proton-cachyos)
with [Xodus](https://github.com/xodus-gaming/xodus) (vendored in `xodus/` as a
git subtree, with full upstream history). The `xodus-service` component is built
alongside Proton and shipped inside the Proton distribution, so no separate Xodus
installation is needed.

Xodus is **off by default**. It is switched on at runtime with an environment
variable.

## Enabling Xodus at runtime

Set `PROTON_ENABLE_XODUS=1` in a game's Steam Launch Options:

```
PROTON_ENABLE_XODUS=1 %command%
```

Equivalently, add `"PROTON_ENABLE_XODUS": "1"` to `user_settings.py` to enable it
for every game, or use `STEAM_COMPAT_CONFIG=xodus` / the `xodus` compat config
string. Any non-`0` value enables it; `0` disables it.

When enabled, the `proton` launcher:

1. Locates the bundled `xodus-service` in `files/bin/` (or `files/bin-arm64/`),
   unless `PROTON_XODUS_SERVICE` points to another executable.
2. Ensures `XDG_RUNTIME_DIR` is set and writable; if the host does not provide
   one, `$STEAM_COMPAT_DATA_PATH/xodus-runtime/` is used.
3. Removes a stale `$XDG_RUNTIME_DIR/xodus.sock`, or reuses an existing live
   Xodus service if one is already listening.
4. Starts `xodus-service` with the same environment as Wine and exports
   `XODUS_SOCKET`, `XODUS_LOG`, `XDG_RUNTIME_DIR` and `PROTON_XODUS=1` to the
   Wine process.
5. Prefers Wine's built-in `xgameruntime.dll` (`WINEDLLOVERRIDES=xgameruntime=b`)
   when the Wine build provides it.
6. Sends `SIGINT` to the service after the game exits so it shuts down cleanly
   and unlinks its socket.

The service is only started for the `run`, `waitforexitandrun` and `runinprefix`
verbs; `getcompatpath`, `getnativepath`, `destroyprefix`, etc. do not launch it.

### Additional runtime variables

| Variable | Description |
| :------- | :---------- |
| `PROTON_ENABLE_XODUS` | `1` (or any non-`0` value) enables the internal Xodus service. Compat config string: `xodus`. |
| `PROTON_XODUS_LOG` | Value for `XODUS_LOG` (tracing filter, e.g. `debug`, `info`, `warn`). Defaults to `info` when `PROTON_LOG` is set, otherwise `warn`. |
| `PROTON_XODUS_SERVICE` | Override the path to `xodus-service`. |
| `XODUS_SOCKET` | Set by Proton to `$XDG_RUNTIME_DIR/xodus.sock` for Wine / `xgameruntime.dll`. |

The bundled `xodus-service` is compiled with the `xodus/key-chain-file` feature,
so credentials are stored in `$HOME/.xodus-keyring.ron` instead of requiring a
D-Bus Secret Service keyring inside the Steam Runtime.

Running Xbox PC titles additionally requires a Wine build containing
`xgameruntime.dll` (see [xodus-gaming/wine](https://github.com/xodus-gaming/wine)
and [docs/xodus/architecture.md](../xodus/docs/xodus/architecture.md)).

## Building

Nothing is pre-compiled in this repository; follow [BUILDING.md](BUILDING.md)
to build Proton yourself. No rebuild of the Proton SDK image is required:

* `Makefile.in` automatically downloads and verifies the official **Rust 1.98.0**
  toolchain into `build/.../xodus-toolchain/` (pinned SHA256 for x86_64 and
  aarch64) and uses it only for the `xodus-service` crate; the SDK's older Rust
  is still used for the rest of Proton.
* `xodus/crates/xodus/build.rs` emits the Rust code for the single
  `XodusMessageType` protobuf enum directly, so **`protoc` is not needed** by
  default (set `PROTOC` to compile the `.proto` file with `prost-build` instead).

To build without the Xodus service:

```bash
../configure.sh --without-xodus
make
```

When Xodus is included, `make` installs `xodus-service` into `files/bin/` (or
`files/bin-arm64/`) and copies the Xodus GPL-3.0 license to `LICENSE.XODUS`.

## Troubleshooting

* **`Resolving github.com ... failed: No address associated with hostname`**
  (or any other download failure from inside the build container, e.g. for
  `contrib/xalia-*.zip`): DNS inside the SteamRT SDK container cannot resolve
  external hosts. Reconfigure the build with host networking or an explicit
  DNS server, for example:

  ```bash
  # Run from your build directory. Adjust the ../ count (or use an absolute
  # path) so it points at <repo>/configure.sh: nested build directories such
  # as build/build-*/ need ../../configure.sh. A shell reporting
  # "Unknown command: ../configure.sh" means the relative path is wrong.
  ../../configure.sh --docker-opts='--network=host'
  # or: ../../configure.sh --docker-opts='--dns=1.1.1.1'
  make
  ```

  Downloads use `WGET ?= wget --tries=5 --waitretry=5 --timeout=60`, which can
  also be overridden (e.g. `make WGET='wget --tries=10'`) for flaky connections.
  The long list of `test cases/...` lines from the `meson` submodule is just
  `rsync --dry-run` output while syncing sources, not an error.

  With rootless Podman the host's `/etc/resolv.conf` is copied into the
  container, but the nameserver in it is often unreachable from inside the
  container's network namespace (its NAT, `slirp4netns`/`pasta`, cannot forward
  DNS to it): on `systemd-resolved` hosts that is the `127.0.0.53` stub
  (inside the container it points at the container itself), and on OpenRC
  hosts using `openresolv`/`dhcpcd` it is typically a LAN/router nameserver
  that the rootless netns cannot query. Confirm by comparing
  `cat /etc/resolv.conf` on the host with
  `podman run --rm <STEAMRT_IMAGE> cat /etc/resolv.conf` and
  `podman run --rm <STEAMRT_IMAGE> getent hosts github.com` in the container.
  Use host networking for the build container (`--docker-opts` is a legacy
  name; the options are passed to `$(CONTAINER_ENGINE) run`, so they work with
  Podman too), which bypasses container DNS entirely and uses the host's
  resolver directly, or pin a public resolver:

  ```bash
  # in your build directory, once (configure.sh refuses in-tree builds from
  # the repo root, so cd into the build dir first; adjust the ../ count for
  # nested build dirs, and re-add any flags from your original configure
  # invocation, e.g. --enable-ccache --build-name=<name>):
  cd build/build-<your-build-name>
  ../../configure.sh --container-engine=podman --docker-opts='--network=host'
  # network-isolated alternative: ../../configure.sh --container-engine=podman --docker-opts='--dns=1.1.1.1 --dns=8.8.8.8'
  make redist
  ```

  No need to redo completed steps: make resumes from the failed download. If
  you would rather not change container networking, pre-seed the downloads on
  the host instead — the URLs are in `Makefile.in`: the `contrib/` tarballs
  (`xalia-*-mono.zip`, `wine-gecko-*.txz`, `wine-mono-*.tar.xz`) go in
  `<repo>/contrib/`, and the Rust toolchain goes in
  `build/.../xodus-toolchain/` (still SHA256-verified by make).

* **`error: failed to parse manifest at .../src-xodus/Cargo.toml`**: the build
  is not using the pinned Rust 1.98 toolchain from `Makefile.in`. Remove
  `build/.../.xodus-x86_64-build` and `build/.../xodus-toolchain/`, then retry.

* **`make: *** [../../Makefile.in:<line>: redist] Error 2` with only
  `WARNING:` lines in the tail** (ffmpeg configure notices, afdko/fontforge
  font warnings such as `subr stack depth exceeded` or `Dropping glyph
  names`): those warnings are non-fatal upstream noise. `redist` Error 2
  just aggregates an earlier failed parallel job. Re-run capturing the full
  log and extract the real failure:

  ```bash
  make redist 2>&1 | tee /tmp/build.log
  grep -nE '\*\*\* .*Error|error:' /tmp/build.log | tail -20
  ```

* **`cd: .../xodus-toolchain/<ver>: No such file or directory` at the
  `.installed` step**: `XODUS_RUST_DIR` was missing the `rust-` prefix of the
  tarball's top-level directory (`rust-<ver>-<arch>-unknown-linux-gnu`), so
  the `cd` always failed. Fixed in `Makefile.in`; the build also extracts
  into a staging directory and verifies `install.sh` before installing.
  Pull the latest branch and retry (the downloaded tarball is reused).

## License

Xodus is licensed under GPL-3.0 (`xodus/LICENSE`, shipped as `LICENSE.XODUS`).
The rest of the Proton distribution retains its existing licenses; see
`dist.LICENSE`.
