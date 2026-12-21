// SPDX-License-Identifier: GPL-3.0-only

use super::element::{CosmicMapped, CosmicMappedKey};
use crate::utils::prelude::*;
use smithay::utils::{IsAlive, Rectangle, Size};
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

type Rect = Rectangle<i32, Local>;
type Profile = (String, i32, i32);

#[derive(Debug, Default)]
struct History(VecDeque<(Profile, Rect)>);

impl History {
    fn change(&mut self, from: &Profile, to: &Profile, rect: Rect, settled: bool) -> Option<Rect> {
        // Never learn the temporary geometry of a head crossed in a hotplug burst.
        if settled && rect.size.w > 0 && rect.size.h > 0 && from.1 > 0 && from.2 > 0 {
            self.0.retain(|(key, _)| key != from);
            self.0.push_front((from.clone(), rect));
            self.0.truncate(16);
        }
        self.0
            .iter()
            .find(|(key, _)| key == to)
            .map(|(_, rect)| *rect)
    }
}

#[derive(Debug, Default)]
pub(super) struct GeometryMemory {
    windows: HashMap<CosmicMappedKey, History>,
    changed: Option<Instant>,
}

impl GeometryMemory {
    pub(super) fn clear(&mut self) {
        self.windows.clear();
        self.changed = None;
    }
    pub(super) fn transition(
        &mut self,
        from: (String, Size<i32, Local>),
        to: (String, Size<i32, Local>),
        windows: impl Iterator<Item = (CosmicMapped, Rect)>,
    ) -> HashMap<CosmicMappedKey, Rect> {
        let from = (from.0, from.1.w, from.1.h);
        let to = (to.0, to.1.w, to.1.h);
        let mut targets = HashMap::new();
        if from == to {
            return targets;
        }
        let settled = self
            .changed
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(900));
        self.changed = Some(Instant::now());
        self.windows.retain(|key, _| key.alive());
        let mut eligible = 0;
        for (window, rect) in windows {
            if !window.alive()
                || !window.is_window()
                || window.is_fullscreen(true)
                || window.is_maximized(true)
                || window.is_minimized()
                || window.is_resizing(true) == Some(true)
                || window.floating_tiled.lock().unwrap().is_some()
                || excluded(&window.active_window().app_id())
            {
                continue;
            }
            eligible += 1;
            let saved = self
                .windows
                .entry(window.key())
                .or_default()
                .change(&from, &to, rect, settled);
            // A first visit has no saved size. Carry an oversized window
            // through the same bounded restore path, including delayed commits.
            let oversized = rect.size.w > to.1 || rect.size.h > to.2;
            if let Some(saved) = saved.or_else(|| oversized.then_some(rect)) {
                targets.insert(window.key(), saved);
            }
        }
        super::log_persistence(
            "floating_layout_changed",
            serde_json::json!({
                "from":from,"to":to,"eligible":eligible,"settled":settled,"matched":targets.len()
            }),
        );
        targets
    }
}

pub(super) fn fit(mut rect: Rect, bounds: Rect) -> Rect {
    rect.size.w = rect.size.w.min(bounds.size.w);
    rect.size.h = rect.size.h.min(bounds.size.h);
    rect.loc.x = rect
        .loc
        .x
        .clamp(bounds.loc.x, bounds.loc.x + bounds.size.w - rect.size.w);
    rect.loc.y = rect
        .loc
        .y
        .clamp(bounds.loc.y, bounds.loc.y + bounds.size.h - rect.size.h);
    rect
}
// Match application identifiers, never unrelated browser or editor titles.
pub fn excluded(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    if id.starts_with("steam_app_") || id.starts_with("steamgameid") {
        return true;
    }
    let id = id.strip_suffix(".exe").unwrap_or(&id);
    let normalized: String = id.chars().filter(char::is_ascii_alphanumeric).collect();
    [
        "gamescope",
        "zenlesszonezero",
        "starrail",
        "honkaistarrail",
        "fpsaimtrainer",
        "kovaak",
        "xxmi",
        "zzmi",
        "srmi",
        "hoyoplay",
        "steamoverlay",
        "gameoverlayui",
        "protontricks",
    ]
    .iter()
    .any(|v| normalized.starts_with(v))
        || matches!(
            normalized.as_str(),
            "zzz"
                | "hsr"
                | "mako"
                | "makolaunch"
                | "iogithubeugeniosegalamako"
                | "steam"
                | "steamwebhelper"
                | "proton"
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(name: &str, w: i32, h: i32) -> Profile {
        (name.into(), w, h)
    }
    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn separate_desktop_stream_and_portrait() {
        let desk = key("DP-1", 2752, 1152);
        let remote = key("Virtual-1", 1280, 720);
        let phone = key("DVI-I-1", 740, 1423);
        let desktop = rect(600, 80, 1680, 900);
        let streaming = rect(10, 45, 800, 590);
        let mut h = History::default();
        assert_eq!(h.change(&desk, &remote, desktop, true), None);
        assert_eq!(h.change(&remote, &phone, streaming, true), None);
        assert_eq!(
            h.change(&phone, &desk, rect(20, 40, 580, 980), true),
            Some(desktop)
        );
        assert_eq!(
            h.change(&desk, &remote, rect(0, 0, 42, 32), false),
            Some(streaming)
        );
        assert_eq!(h.change(&remote, &desk, streaming, true), Some(desktop));
    }

    #[test]
    fn geometry_is_bounded_and_edits_replace_previous_profile() {
        let mut h = History::default();
        let a = key("DP-1", 1920, 1080);
        let b = key("DP-2", 1920, 1080);
        let edited = rect(300, 40, 800, 600);
        h.change(&a, &b, rect(0, 0, 20, 20), true);
        h.change(&a, &b, edited, true);
        assert_eq!(h.change(&b, &a, rect(5, 5, 600, 400), true), Some(edited));
        for i in 1..40 {
            h.change(&key("DP-1", i, 100), &b, edited, true);
        }
        assert_eq!(h.0.len(), 16);
        assert_eq!(fit(edited, rect(0, 50, 720, 800)), rect(0, 50, 720, 600));
    }

    #[test]
    fn games_are_excluded_but_normal_wine_clients_are_eligible() {
        for app in [
            "gamescope",
            "steam_app_824270",
            "ZenlessZoneZero.exe",
            "StarRail.exe",
            "FPSAimTrainer-Win64-Shipping.exe",
            "ZZMI",
        ] {
            assert!(excluded(app));
        }
        for app in ["Wine", "Nagram", "Paseo", "editor.exe"] {
            assert!(!excluded(app));
        }
    }
}
