# cosmic-comp for CachyOS

An independent downstream compositor based on [System76 COSMIC 1.12.0](https://github.com/pop-os/cosmic-comp/tree/epoch-1.12.0). The `cachyos` branch targets display transitions between physical monitors and virtual streaming outputs. It keeps the stock COSMIC dependencies.

## Display fixes and credits

Thanks to [Kora Desktop](https://github.com/kora-desktop/cosmic-comp) and the upstream COSMIC contributors.

| Source | Change in this fork |
| --- | --- |
| [Kora · Ericky Dos Santos · fc80a6a](https://github.com/kora-desktop/cosmic-comp/commit/fc80a6a631c34aea9110be71a7a963cd9a346afc) | Cherry-picked the mirroring crash fix. A late frame can report presentation feedback without a workspace index. This supersedes our earlier guard that skipped all feedback for detached outputs. |
| [Kora · Ericky Dos Santos · 3897d7d](https://github.com/kora-desktop/cosmic-comp/commit/3897d7d90bb36c000d6e57348be08763a6c549c5) | Adapted layer placement and four tests to the 1.12 pending layer queue. Close surfaces targeting a vanished output so they do not duplicate a panel on another screen. |
| [COSMIC · 46419bf](https://github.com/pop-os/cosmic-comp/commit/46419bf3d21f6b583fb99e776a7da2e588886589) | Guard input during gaps with no outputs and repair seat assignments when an output returns. |
| [Kora workspace restoration reference](https://github.com/kora-desktop/cosmic-comp/commit/97e1700963d873caee80fcd2ad69bcb068b9522b) | Local implementation remembers the active workspace by live handle for each returning connector in output-bound mode. |
| Local focus recovery | Skip focus lookup and repair when a detached display has no active workspace. |

The fork does not include Kora's streaming services. Test display removal, reconnect, panel placement and focus on a disposable session before relying on the build for remote access.

## Remote display coordination

COSMIC samples the existing exclusive locks in `$XDG_RUNTIME_DIR` when testing, applying, loading or saving output layouts. The KRdp helper holds `krdp-display.lock` for the `KRDP Phone` display. The Hermes listener holds `cosmic-hermes.lock` for `Hermes KMS`. Unlocked files are ignored. Missing helpers leave normal COSMIC behavior intact.

* COSMIC identifies the requesting peer through Wayland credentials and its systemd service. KRdp and Hermes may take down their own displays. Requests to disable or mirror the other service’s active display fail. Unidentified clients retain the overlap guard.
* On hotplug, COSMIC skips a saved layout that would disable or mirror an owned head. It uses the existing fallback layout and backend validation.
* When Hermes is already the sole output, a physical monitor reconnect keeps the live Hermes mode and leaves the physical heads disabled. Removing Hermes restores normal profile selection. Mixed KRdp sessions are excluded.
* During setup, overlap and teardown, temporary physical layouts stay out of `outputs.ron`. A single matching remote session retains its separate profile. Physical settings edited during the protected interval must be saved again after disconnect.

The helpers timestamp their lock files at session start. COSMIC cancels pending requests if the lock state or timestamp changes. Older helpers retain lock detection but can miss fast reconnects. These checks are advisory and cannot prevent kernel connector removal or arbitrate competing mode changes. The existing helpers still handle virtual display creation, capture, recovery and teardown. RustDesk can share the current desktop without acquiring a lock.

Run `tests/geometry.sh` with the compositor binary as its argument to check profile protection and window restoration under Xvfb. The test uses simulated helper locks and requires flock. Set `TEST_XWAYLAND=1` to also test X11 resize requests with asymmetric shadow margins using libX11.

## Display history

Each floating layout remembers up to 16 connector and logical size combinations per live window. On return the compositor fits the saved rectangle inside the usable area. Changes within 900 ms of another transition skip recording the intermediate layout. Repeated layout passes can reuse the requested geometry for up to 500 ms while the client responds.

History lasts for the session. Explicit workspace moves reset layout history. The compositor skips stacks, tiled, maximized, fullscreen, minimized and actively resizing windows, plus known game and launcher IDs. Ordinary Wine clients remain eligible.

The session compositor holds `$XDG_RUNTIME_DIR/cosmic-native-geometry.lock`. A compatible cosmic-xgeometry watcher detects it at startup and keeps crash recovery active. Hermes and RDP still manage their own output lifetimes. The journal events `floating_layout_changed` and `workspace_restored` use `cosmic.desktop.persistence.v1` and omit window titles.

Run `tests/geometry.sh /path/to/cosmic-comp` with Xvfb, D-Bus, Mesa, cosmic-randr, a C compiler, Wayland development files and wayland-protocols installed. The test uses an isolated runtime directory and a software-rendered nested compositor.

## Contributions

AI-assisted code, tests and documentation are welcome here. Disclose substantial assistance, review the result, and include test evidence and source attribution. This fork was developed with AI assistance. Target `Eldcerust/cosmic-comp` on `cachyos`. Other projects set their own contribution policies.

## Development

This project uses [just](https://github.com/casey/just) as a command runner.

### Available Commands

#### Building
- `just build-debug` - Compile with debug profile
- `just build-release` - Compile with release profile (default)
- `just build-vendored` - Compile release profile with vendored dependencies
    - Requires vendoring first, which can be done with `just vendor`

#### Code Quality
- `just check` - Run clippy linter with pedantic warnings

#### Installation
- `just install` - Install binary and configuration files
- `just install-bare-session` - Install with bare session files (wayland session, systemd units)
- `just uninstall` - Remove installed files
- `just uninstall-bare-session` - Remove installed files including bare session files

#### Cleanup
- `just clean` - Run `cargo clean`
- `just clean-dist` - Run `cargo clean` and remove vendored dependencies

#### Vendoring
- `just vendor` - Vendor dependencies locally and create vendor.tar
- `just vendor-extract` - Extract vendored dependencies from vendor.tar

## Display diagnostics

The compositor records `output_added` and `output_removed` in the user journal. Filter by `F_COSMIC_SCHEMA=cosmic.desktop.persistence.v1`. MESSAGE contains JSON with the output name and current mode when available. Refresh rates use millihertz. The transition counter is local to each process. Correlate compositor and external recovery events by boot ID and timestamp.
