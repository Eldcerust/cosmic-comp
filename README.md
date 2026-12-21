# cosmic-comp for CachyOS

An independent downstream compositor based on [System76 COSMIC 1.12.0](https://github.com/pop-os/cosmic-comp/tree/epoch-1.12.0). The `cachyos` branch targets display transitions between physical monitors and virtual streaming outputs. It keeps the stock COSMIC dependencies.

## Display fixes and credits

Thanks to [Kora Desktop](https://github.com/kora-desktop/cosmic-comp) and the upstream COSMIC contributors.

| Source | Change in this fork |
| --- | --- |
| [Kora · Ericky Dos Santos · fc80a6a](https://github.com/kora-desktop/cosmic-comp/commit/fc80a6a631c34aea9110be71a7a963cd9a346afc) | Cherry-picked the mirroring crash fix. A late frame can report presentation feedback without a workspace index. This supersedes our earlier guard that skipped all feedback for detached outputs. |
| [Kora · Ericky Dos Santos · 3897d7d](https://github.com/kora-desktop/cosmic-comp/commit/3897d7d90bb36c000d6e57348be08763a6c549c5) | Adapted layer placement and four tests to the 1.12 pending layer queue. Close surfaces targeting a vanished output so they do not duplicate a panel on another screen. |
| [COSMIC · 46419bf](https://github.com/pop-os/cosmic-comp/commit/46419bf3d21f6b583fb99e776a7da2e588886589) | Guard input during gaps with no outputs and repair seat assignments when an output returns. |
| Local focus recovery | Skip focus lookup and repair when a detached display has no active workspace. |

The fork does not include Kora's streaming services. Test display removal, reconnect, panel placement and focus on a disposable session before relying on the build for remote access.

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
