// SPDX-License-Identifier: GPL-3.0-only

fn main() {
    // A process-scoped lock lets the external recovery service stand down for
    // geometry only. The kernel releases it even on an unclean compositor exit.
    let _persistence = std::env::var_os("COSMIC_SESSION_SOCK")
        .and_then(|_| std::env::var_os("XDG_RUNTIME_DIR"))
        .and_then(|dir| {
            std::fs::File::options()
                .create(true)
                .append(true)
                .open(std::path::PathBuf::from(dir).join("cosmic-native-geometry.lock"))
                .ok()
        })
        .filter(|f| f.try_lock().is_ok());
    if let Err(err) = cosmic_comp::run(Default::default()) {
        tracing::error!("Error occured in main(): {}", err);
        std::process::exit(1);
    }
}
