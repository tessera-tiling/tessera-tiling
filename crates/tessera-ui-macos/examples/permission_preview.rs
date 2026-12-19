// SPDX-License-Identifier: GPL-3.0-or-later
//! Renders the Accessibility permissions page to PNGs, in both
//! appearances, without showing a window or reaching the system permission prompt.
//!
//! `cargo run -p tessera-ui-macos --example permission_preview -- <dir> [locale]`
#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use tessera_ui::preferences::pages::permission::PermissionPageState;
    use tessera_ui_macos::preferences::permission::content_id;
    use tessera_ui_macos::preferences::permission::view::{Preview, render_preview};

    /// The page after the probe answered `trusted` in turn, as the grant reaches a state.
    fn page_after(trusted: &[bool]) -> Preview {
        let mut page = PermissionPageState::new(&content_id());
        for answer in trusted {
            page.observe(*answer);
        }
        Preview::Page(page)
    }

    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().ok_or("usage: <dir> [locale]")?);
    let locale = args.next().unwrap_or_else(|| "en".to_owned());
    std::fs::create_dir_all(&dir)?;
    let shots: [(&str, &[bool]); 3] = [
        ("page-granted", &[true]),
        ("page-denied", &[false]),
        ("page-revoked", &[true, false]),
    ];
    for (name, trusted) in shots {
        for (mode, dark) in [("light", false), ("dark", true)] {
            let path = dir.join(format!("{name}-{mode}.png"));
            render_preview(page_after(trusted), &locale, dark, &path)?;
        }
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
