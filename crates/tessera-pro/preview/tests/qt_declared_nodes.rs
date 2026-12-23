// SPDX-License-Identifier: Elastic-2.0
//! Run the same provider assertions in a process with contributed sections registered.
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code)]
#[path = "../../../tessera-ui-qt/tests/qt_ui/pages/areas_common.rs"]
mod areas_common;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code)]
#[path = "../../../tessera-ui-qt/tests/qt_ui/pages/declared_nodes.rs"]
mod declared_nodes;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[allow(dead_code, unused_imports)]
#[path = "../../../tessera-ui-qt/tests/support/mod.rs"]
mod support;

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    fn every_text_the_core_declares_is_drawn_on_every_page() {
        use tessera_pro::preferences;
        for page in ["pro", "sync"] {
            let extension = tessera_pro_preview::for_capture_page(page);
            let mut model = areas_common::model();
            (extension.reference)(&mut model);
            let expected: Vec<_> = preferences::SECTIONS
                .iter()
                .filter(|s| s.id.offered(&model))
                .map(|s| s.id)
                .collect();
            assert_eq!(expected.len(), if page == "pro" { 1 } else { 5 });
            let open = support::fixtures::OpenWindow::builder()
                .model(model)
                .sections(extension.sections)
                .windows(areas_common::windows())
                .open();
            declared_nodes::check_pages(&open, &expected);
        }
    }
    support::run_binary(
        "qt_declared_nodes",
        &[(
            "every_text_the_core_declares_is_drawn_on_every_page",
            every_text_the_core_declares_is_drawn_on_every_page,
        )],
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    eprintln!("UNRUN Qt unavailable");
    std::process::ExitCode::from(3)
}
