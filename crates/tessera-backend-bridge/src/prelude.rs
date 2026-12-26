// SPDX-License-Identifier: GPL-3.0-or-later
//! The DTO helpers both compositor scripts share: plain functions that turn what a compositor
//! read into wire values (state facts, size limits). Each script ships one rendered copy, the way
//! it ships the [`crate::ExtensionPolicy`] values.

/// The license header of `prelude.js`: file metadata of the source, not of a script that ships
/// the helpers (each script carries its own license header).
const SPDX_HEADER: &str = "// SPDX-License-Identifier: GPL-3.0-or-later\n";

/// The helpers as top-level functions, for a script that runs them in its own scope.
pub const SCRIPT_PRELUDE: &str = include_str!("prelude.js").split_at(SPDX_HEADER.len()).1;

/// The helpers as an ES module that exports every function.
#[must_use]
pub fn render_prelude_module() -> String {
    SCRIPT_PRELUDE
        .lines()
        .chain(tessera_backend::facets::GNOME_SHORTCUT_SCRIPT.lines())
        .map(|line| {
            if line.starts_with("function ") {
                format!("export {line}\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_module_exports_every_function_the_script_declares() {
        let declared = SCRIPT_PRELUDE
            .lines()
            .chain(tessera_backend::facets::GNOME_SHORTCUT_SCRIPT.lines())
            .filter(|line| line.starts_with("function "))
            .count();
        let module = render_prelude_module();
        let exported = module
            .lines()
            .filter(|line| line.starts_with("export function "))
            .count();
        assert!(declared >= 4);
        assert_eq!(declared, exported);
        assert!(!module.lines().any(|line| line.starts_with("function ")));
    }

    #[test]
    fn neither_rendered_form_carries_the_source_license_header() {
        assert!(include_str!("prelude.js").starts_with(SPDX_HEADER));
        for rendered in [SCRIPT_PRELUDE, &render_prelude_module()] {
            assert!(rendered.starts_with("// A boolean"));
            assert!(!rendered.contains("SPDX-License-Identifier"));
        }
    }
}
