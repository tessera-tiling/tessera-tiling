// SPDX-License-Identifier: GPL-3.0-or-later
//! The environment contract the capture previews share: every `TESSERA_PREVIEW_*`
//! (plus `TESSERA_LANG` and the GTK session mechanics) in one place, with the
//! same keys and defaults the previews always had.
//!
//! Example-only, included by the `tessera-ui-gtk` and `tessera-ui-adwaita`
//! previews through `#[path]` next to `preferences_state_driver.rs` (no new
//! crate): `from_env()` owns every `std::env` read, and `from_map()` is the
//! test seam (inject values without touching the process environment). Env
//! keys and defaults are unchanged; each preview keeps its own defaults.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The raw preview environment: string knobs, file knobs (which may not be
/// UTF-8, so they come from `var_os`), and presence flags.
#[derive(Debug, Default)]
pub struct PreviewConfig {
    strings: HashMap<String, String>,
    paths: HashMap<String, PathBuf>,
    wayland: bool,
    editor: bool,
}

impl PreviewConfig {
    /// Reads the documented preview environment of the process.
    pub fn from_env() -> Self {
        const STRING_KEYS: &[&str] = &[
            "TESSERA_PREVIEW_OUT",
            "TESSERA_PREVIEW_PAGE",
            "TESSERA_PREVIEW_APPEARANCE",
            "TESSERA_PREVIEW_SIZE",
            "TESSERA_PREVIEW_SCROLL",
            "TESSERA_PREVIEW_SWITCH_TO",
            "TESSERA_PREVIEW_SEARCH",
            "TESSERA_PREVIEW_ANY_COLLAPSE",
            "TESSERA_PREVIEW_HOLD",
            "TESSERA_PREVIEW_HOLD_WIDTH",
            "TESSERA_PREVIEW_STATE",
            "TESSERA_PREVIEW_MEASURE_INTERACTION",
            "TESSERA_LANG",
            "GTK_THEME",
            "XDG_CURRENT_DESKTOP",
        ];
        const PATH_KEYS: &[&str] = &[
            "TESSERA_PREVIEW_WID",
            "TESSERA_PREVIEW_DONE",
            "TESSERA_PREVIEW_MEASURE",
        ];
        let mut cfg = Self::default();
        for key in STRING_KEYS {
            if let Ok(value) = std::env::var(key) {
                cfg.strings.insert((*key).to_owned(), value);
            }
        }
        for key in PATH_KEYS {
            if let Some(value) = std::env::var_os(key) {
                cfg.paths.insert((*key).to_owned(), PathBuf::from(value));
            }
        }
        cfg.wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        cfg.editor = std::env::var_os("TESSERA_PREVIEW_EDITOR").is_some();
        cfg
    }

    /// Builds the same config from injected values (no process environment).
    pub fn from_map(values: &HashMap<String, String>) -> Self {
        let mut cfg = Self::default();
        for (key, value) in values {
            match key.as_str() {
                "TESSERA_PREVIEW_WID" | "TESSERA_PREVIEW_DONE" | "TESSERA_PREVIEW_MEASURE" => {
                    cfg.paths.insert(key.clone(), PathBuf::from(value));
                }
                "WAYLAND_DISPLAY" => {
                    cfg.strings.insert(key.clone(), value.clone());
                    cfg.wayland = true;
                }
                "TESSERA_PREVIEW_EDITOR" => {
                    cfg.strings.insert(key.clone(), value.clone());
                    cfg.editor = true;
                }
                _ => {
                    cfg.strings.insert(key.clone(), value.clone());
                }
            }
        }
        cfg
    }

    /// Raw string knob, if the environment (or map) sets it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.strings.get(key).map(String::as_str)
    }

    /// Raw file knob, if set.
    pub fn path(&self, key: &str) -> Option<&Path> {
        self.paths.get(key).map(PathBuf::as_path)
    }

    fn string(&self, key: &str) -> Option<String> {
        self.strings.get(key).cloned()
    }

    fn file(&self, key: &str) -> Option<PathBuf> {
        self.paths.get(key).cloned()
    }

    pub fn out(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_OUT")
    }

    pub fn page(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_PAGE")
    }

    pub fn appearance(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_APPEARANCE")
    }

    pub fn size(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_SIZE")
    }

    pub fn lang(&self) -> Option<String> {
        self.string("TESSERA_LANG")
    }

    pub fn state(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_STATE")
    }

    pub fn scroll(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_SCROLL")
    }

    /// The page the window switches to, through its sidebar row, after the page scrolled to its end.
    pub fn switch_to(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_SWITCH_TO")
    }

    pub fn search(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_SEARCH")
    }

    pub fn hold(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_HOLD")
    }

    pub fn any_collapse(&self) -> bool {
        self.string("TESSERA_PREVIEW_ANY_COLLAPSE").is_some()
    }

    pub fn hold_width(&self) -> Option<String> {
        self.string("TESSERA_PREVIEW_HOLD_WIDTH")
    }

    pub fn gtk_theme(&self) -> Option<String> {
        self.string("GTK_THEME")
    }

    pub fn xdg_desktop(&self) -> Option<String> {
        self.string("XDG_CURRENT_DESKTOP")
    }

    pub fn wid(&self) -> Option<PathBuf> {
        self.file("TESSERA_PREVIEW_WID")
    }

    pub fn done(&self) -> Option<PathBuf> {
        self.file("TESSERA_PREVIEW_DONE")
    }

    pub fn measure(&self) -> Option<PathBuf> {
        self.file("TESSERA_PREVIEW_MEASURE")
    }

    /// Whether `WAYLAND_DISPLAY` is set (the display is Wayland).
    pub fn wayland(&self) -> bool {
        self.wayland
    }

    /// Whether `TESSERA_PREVIEW_EDITOR` is set (capture the rule editor too).
    pub fn editor(&self) -> bool {
        self.editor
    }
}
