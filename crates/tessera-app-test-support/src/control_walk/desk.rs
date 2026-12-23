// SPDX-License-Identifier: GPL-3.0-or-later
//! The computer the walk runs on: its files, its monitors and its windows.

use std::path::PathBuf;
use std::sync::Arc;

use tessera_app::{Extensions, LicenseState};
use tessera_ui::{ArrangementChoice, Platform};

use crate::FakeCustomLayouts;
use crate::harness::{SCREEN_A, SCREEN_B, Shared, free, pro, rect, snapshot, window};

/// The computer the walk runs on: a desktop of two monitors and five windows, each monitor saved
/// under a key that is not its name, as macOS saves its displays.
#[derive(Clone, Copy)]
pub struct Desk {
    /// The configuration file each session starts from.
    pub configuration: &'static str,
    pub present: fn(&mut tessera_ui::PreferencesModel),
    pub approval_required: bool,
    pub platform: Platform,
    pub arrangement: ArrangementChoice,
    /// What the build adds to the core.
    pub extensions: fn() -> Extensions,
    pub access: fn() -> LicenseState,
}

impl Desk {
    /// The desk of the public build, with every Pro feature available.
    pub fn public(configuration: &'static str, platform: Platform) -> Self {
        Self {
            configuration,
            present: |_| {},
            approval_required: false,
            platform,
            arrangement: ArrangementChoice::Shared,
            extensions: || {
                let spiral = || FakeCustomLayouts::with_scripts(&[("spiral", "")]);
                Extensions::none()
                    .with_custom_layouts(move || Box::new(spiral()))
                    .with_license(crate::extension::FakeLicense(free()))
                    .with_mcp_tools(["list_windows", "select_layout"].map(|name| {
                        tessera_ui::preferences::McpToolRow {
                            name: name.to_owned(),
                            mutates: name == "select_layout",
                        }
                    }))
            },
            access: pro,
        }
    }

    /// Keep the private files alive for a sequence of edits in the same window.
    pub fn exercise(
        self,
        section: tessera_ui::preferences::navigation::SectionId,
        run: impl FnOnce(&mut super::Bench),
    ) {
        let running = self.set_up();
        let mut bench = super::Bench::open(&running, section);
        assert_eq!(bench.window.shown(), section);
        run(&mut bench);
    }

    /// Give the first frame an application identity so it can be saved in a session.
    pub fn exercise_with_window(
        self,
        section: tessera_ui::preferences::navigation::SectionId,
        run: impl FnOnce(&mut super::Bench),
    ) {
        let running = self.set_up();
        running.shared.metadata.lock().unwrap().insert(
            tessera_backend::WindowId::new(1),
            crate::harness::app_metadata("editor", "Editor", "Notes"),
        );
        let mut bench = super::Bench::open(&running, section);
        assert_eq!(bench.window.shown(), section);
        run(&mut bench);
    }

    /// Reopen the same file without replacing the window under test.
    pub fn with_restart(
        self,
        section: tessera_ui::preferences::navigation::SectionId,
        run: impl FnOnce(&mut super::Bench, &dyn Fn() -> super::Bench),
    ) {
        let running = self.set_up();
        let open = || super::Bench::open(&running, section);
        run(&mut open(), &open);
    }

    pub(super) fn set_up(self) -> Running {
        let dir = tempfile::tempdir().unwrap();
        // A folder of its own: sync refuses a folder inside the one with the settings.
        let config = dir.path().join("config").join("tessera.yml");
        std::fs::create_dir(dir.path().join("config")).unwrap();
        let independent = self.arrangement == ArrangementChoice::IndependentPerOutput;
        let arrangement = format!("independent-layouts-per-output: {independent}\n");
        std::fs::write(&config, arrangement + self.configuration).unwrap();
        let shared = Arc::new(Shared::default());
        *shared.apply_frames.lock().unwrap() = true;
        let mut desktop = snapshot();
        for (id, output, x) in [(4, SCREEN_A, 100), (5, SCREEN_B, 1100)] {
            desktop
                .windows
                .push(window(id, output, rect(x, 100, 600, 600)));
        }
        *shared.inventory.lock().unwrap() = Some(desktop);
        *shared.handles.lock().unwrap() = [
            (SCREEN_A, "11111111-AAAA-4AAA-8AAA-111111111111".to_owned()),
            (SCREEN_B, "22222222-BBBB-4BBB-8BBB-222222222222".to_owned()),
        ]
        .map(|(output, handle)| {
            let older_keys = Vec::new();
            (output, tessera_backend::OutputHandle { handle, older_keys })
        })
        .into();
        Running {
            desk: self,
            shared,
            config,
            _dir: dir,
        }
    }
}

/// A desk with its files and windows.
pub(super) struct Running {
    pub(super) desk: Desk,
    pub(super) shared: Arc<Shared>,
    pub(super) config: PathBuf,
    _dir: tempfile::TempDir,
}

impl Running {
    pub(super) fn frames(&self) -> String {
        let inventory = self.shared.inventory.lock().unwrap();
        let windows = &inventory.as_ref().expect("the desk has windows").windows;
        format!(
            "{:?}",
            windows.iter().map(|one| one.frame).collect::<Vec<_>>()
        )
    }

    /// What the engine holds: where the windows are and which keys are registered.
    pub(super) fn engine(&self) -> (String, String) {
        let keys = self.shared.shortcut_registrations.lock().unwrap();
        (self.frames(), format!("{:?}", keys.last()))
    }
}
