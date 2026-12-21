// SPDX-License-Identifier: GPL-3.0-only

//! Sample helper ownership only at output transactions. No work on the frame path.
use std::{
    fs::{File, TryLockError},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sessions {
    krdp: bool,
    hermes: bool,
}

fn held(path: &Path) -> bool {
    // Never create a marker or wait for the helper (it may be waiting on us).
    use rustix::fs::{Mode, OFlags, open};
    open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

impl Sessions {
    pub fn current() -> Self {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(|dir| Self::read(Path::new(&dir)))
            .unwrap_or_default()
    }

    fn read(dir: &Path) -> Self {
        Self {
            krdp: held(&dir.join("krdp-display.lock")),
            hermes: held(&dir.join("cosmic-hermes.lock")),
        }
    }

    // Connector names can be reused by unrelated EVDI devices.
    pub fn owns(self, model: &str) -> bool {
        match model.trim() {
            "KRDP Phone" => self.krdp,
            "Hermes KMS" => self.hermes,
            _ => false,
        }
    }

    // The protocol has no session identity. A lone helper must be free to
    // disable its own output before releasing its lock during teardown.
    pub fn conflicts(self, model: &str) -> bool {
        self.krdp && self.hermes && self.owns(model)
    }

    pub fn transient(self, models: impl Iterator<Item = impl AsRef<str>>) -> bool {
        // Protect physical profiles during startup and teardown too, even when
        // the virtual connector isn't present. Keep mixed sessions ephemeral.
        if !self.krdp && !self.hermes {
            return false;
        }
        let mut phone = false;
        let mut stream = false;
        for model in models {
            match model.as_ref().trim() {
                "KRDP Phone" => phone = true,
                "Hermes KMS" => stream = true,
                _ => {}
            }
        }
        !((phone && !stream && self.krdp && !self.hermes)
            || (stream && !phone && self.hermes && !self.krdp))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_exit_releases_ownership_even_with_stale_files() {
        let dir = std::env::temp_dir().join(format!("cosmic-coordinator-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        assert_eq!(Sessions::read(&dir), Sessions::default());
        let phone = File::create(dir.join("krdp-display.lock")).unwrap();
        let stream = File::create(dir.join("cosmic-hermes.lock")).unwrap();
        phone.try_lock().unwrap();
        stream.try_lock().unwrap();
        let both = Sessions::read(&dir);
        assert!(both.owns("KRDP Phone") && both.owns("Hermes KMS"));
        assert!(both.conflicts("KRDP Phone"));
        assert!(both.conflicts("Hermes KMS"));
        assert!(!both.conflicts("APOLLO VDISP"));
        drop(phone);
        let remaining = Sessions::read(&dir);
        assert!(!remaining.owns("KRDP Phone") && remaining.owns("Hermes KMS"));
        assert!(!remaining.conflicts("Hermes KMS"));
        drop(stream);
        assert_eq!(Sessions::read(&dir), Sessions::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preserve_desktop_during_handoff() {
        let phone = Sessions {
            krdp: true,
            hermes: false,
        };
        let both = Sessions {
            hermes: true,
            ..phone
        };
        assert!(phone.transient(["Desktop"].into_iter()));
        assert!(!phone.transient(["Desktop", "KRDP Phone"].into_iter()));
        assert!(both.transient(["Desktop", "KRDP Phone", "Hermes KMS"].into_iter()));
        assert!(both.transient(["Hermes KMS"].into_iter()));
        assert!(!Sessions::default().transient(["Desktop"].into_iter()));
    }
}
