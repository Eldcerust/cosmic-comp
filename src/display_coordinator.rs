// SPDX-License-Identifier: GPL-3.0-only

//! Sample helper ownership only at output transactions. No work on the frame path.
use cosmic_comp_config::output::comp::{OutputConfig, OutputInfo, OutputState};
use std::{
    fs::{File, TryLockError},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sessions {
    krdp: bool,
    ids: [Option<u64>; 2],
    hermes: bool,
}

fn held(path: &Path) -> Option<u64> {
    // Never create a marker or wait for the helper (it may be waiting on us).
    use rustix::fs::{Mode, OFlags, open};
    open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .ok()
    .and_then(|file| {
        if !matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)) {
            return None;
        }
        Some(
            file.metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos() as u64),
        )
    })
}

impl Sessions {
    pub fn current() -> Self {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(|dir| Self::read(Path::new(&dir)))
            .unwrap_or_default()
    }

    fn read(dir: &Path) -> Self {
        let ids = [
            held(&dir.join("krdp-display.lock")),
            held(&dir.join("cosmic-hermes.lock")),
        ];
        Self {
            krdp: ids[0].is_some(),
            hermes: ids[1].is_some(),
            ids,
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

    pub fn hermes_layout(
        self,
        active: &str,
        live: &OutputConfig,
        infos: &[OutputInfo],
        current: impl Fn(&str) -> Option<OutputConfig>,
    ) -> Option<Vec<OutputConfig>> {
        if !self.hermes
            || self.krdp
            || live.enabled != OutputState::Enabled
            || !infos
                .iter()
                .any(|i| i.connector == active && i.model.trim() == "Hermes KMS")
            || infos.iter().any(|i| {
                i.model.trim() == "KRDP Phone"
                    || (i.model.trim() == "Hermes KMS" && i.connector != active)
            })
        {
            return None;
        }
        infos
            .iter()
            .map(|i| {
                if i.connector == active {
                    return Some(live.clone());
                }
                let mut config = current(&i.connector)?;
                config.enabled = OutputState::Disabled;
                config.xwayland_primary = false;
                Some(config)
            })
            .collect()
    }

    // A saved connector combination can describe a previous phone rotation.
    // Keep the current EVDI mode and physical scale through intermediate
    // hotplugs. The final physical profile is still restored by COSMIC.
    pub fn merge_phone_layout(
        self,
        model: &str,
        current: &cosmic_comp_config::output::comp::OutputConfig,
        saved: &mut cosmic_comp_config::output::comp::OutputConfig,
    ) {
        if !self.krdp || self.hermes {
            return;
        }
        if model.trim() == "KRDP Phone" {
            saved.mode = current.mode;
            saved.scale = 1.0;
        } else {
            saved.scale = current.scale;
        }
    }

    pub fn conflicts(self, model: &str, service: Option<&str>) -> bool {
        if !self.owns(model) {
            return false;
        }
        match service {
            Some("krdpserver-fixed.service") => model.trim() != "KRDP Phone",
            Some("hermes.service" | "hermes-refresh.service") => model.trim() != "Hermes KMS",
            _ => self.krdp && self.hermes,
        }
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
        assert!(both.conflicts("KRDP Phone", None));
        assert!(both.conflicts("Hermes KMS", None));
        assert!(!both.conflicts("APOLLO VDISP", None));
        assert!(!both.conflicts("KRDP Phone", Some("krdpserver-fixed.service")));
        assert!(both.conflicts("Hermes KMS", Some("krdpserver-fixed.service")));
        assert!(both.conflicts("KRDP Phone", Some("hermes.service")));
        assert!(!both.conflicts("Hermes KMS", Some("hermes.service")));
        phone.set_modified(std::time::UNIX_EPOCH).unwrap();
        assert_ne!(both, Sessions::read(&dir));
        drop(phone);
        let remaining = Sessions::read(&dir);
        assert!(!remaining.owns("KRDP Phone") && remaining.owns("Hermes KMS"));
        assert!(!remaining.conflicts("Hermes KMS", None));
        drop(stream);
        assert_eq!(Sessions::read(&dir), Sessions::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preserve_desktop_during_handoff() {
        let phone = Sessions {
            krdp: true,
            ids: [Some(1), None],
            hermes: false,
        };
        let both = Sessions {
            hermes: true,
            ids: [Some(1), Some(2)],
            ..phone
        };
        use cosmic_comp_config::output::comp::OutputConfig;
        let current = OutputConfig {
            mode: ((1536, 786), None),
            scale: 1.25,
            ..Default::default()
        };
        let mut saved = OutputConfig {
            mode: ((740, 1423), None),
            ..Default::default()
        };
        phone.merge_phone_layout("KRDP Phone", &current, &mut saved);
        assert_eq!(saved.mode, current.mode);
        assert_eq!(saved.scale, 1.);
        phone.merge_phone_layout("Mi Monitor", &current, &mut saved);
        assert_eq!(saved.scale, 1.25);
        assert!(phone.transient(["Desktop"].into_iter()));
        assert!(!phone.transient(["Desktop", "KRDP Phone"].into_iter()));
        assert!(both.transient(["Desktop", "KRDP Phone", "Hermes KMS"].into_iter()));
        assert!(both.transient(["Hermes KMS"].into_iter()));
        assert!(!Sessions::default().transient(["Desktop"].into_iter()));
    }

    #[test]
    fn hermes_hotplug_keeps_live_mode_until_teardown() {
        let session = Sessions {
            hermes: true,
            ..Default::default()
        };
        let live = OutputConfig {
            mode: ((1920, 1080), Some(119965)),
            ..Default::default()
        };
        let head = |n: &str, m: &str| OutputInfo {
            connector: n.into(),
            make: String::new(),
            model: m.into(),
        };
        let mut heads = vec![
            head("DP-1", "Desktop"),
            head("DP-2", "Desktop"),
            head("Virtual-1", "Hermes KMS"),
        ];
        let resolve = |s: Sessions, heads: &[OutputInfo]| {
            s.hermes_layout("Virtual-1", &live, heads, |_| Some(OutputConfig::default()))
        };
        let result = resolve(session, &heads).unwrap();
        assert!(
            result[..2]
                .iter()
                .all(|c| c.enabled == OutputState::Disabled)
        );
        assert_eq!(result[2], live);
        assert!(resolve(Sessions::default(), &heads).is_none());
        assert!(
            resolve(
                Sessions {
                    krdp: true,
                    ..session
                },
                &heads
            )
            .is_none()
        );
        heads.pop();
        assert!(resolve(session, &heads).is_none());
    }
}
