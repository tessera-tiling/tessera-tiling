// SPDX-License-Identifier: GPL-3.0-or-later
//! The divergence the session reports when a window did not follow: one row per kind and
//! the sentence each row reads, in every shipped locale.

use tessera_core::WorkspaceId;
use tessera_core::conciliation::{Divergence, DivergenceKind};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::{DivergenceRow, divergence_text};

/// One divergence row per kind; two of the windows publish no class.
fn divergence_rows() -> Vec<DivergenceRow> {
    let rect = |x: i32, y: i32, width: u32, height: u32| {
        Rect::new(x, y, width, height).expect("valid rect")
    };
    let row = |window: u64, kind: DivergenceKind, app: Option<&str>| DivergenceRow {
        divergence: Divergence {
            window: WindowId::new(window),
            kind,
            attempts: 2,
            exhausted: true,
        },
        app: app.map(str::to_owned),
    };
    vec![
        row(
            4,
            DivergenceKind::FrameMismatch {
                requested: rect(0, 0, 500, 800),
                observed: rect(20, 20, 600, 600),
            },
            Some("firefox"),
        ),
        row(7, DivergenceKind::StillMapped, None),
        row(
            9,
            DivergenceKind::WrongWorkspace {
                expected: WorkspaceId::new(2),
                observed: WorkspaceId::new(0),
            },
            Some("xterm"),
        ),
        row(11, DivergenceKind::Missing, None),
    ]
}

/// `$attempts` is a number the catalog pluralizes, and `$app` is an
/// argument of its own, placed by the catalog, in every locale.
#[test]
fn divergence_sentences_pluralize_attempts_and_place_the_app() {
    let sentence = |locale: &str, attempts: u8, app: Option<&str>| {
        let row = DivergenceRow {
            divergence: Divergence {
                window: WindowId::new(7),
                kind: DivergenceKind::StillMapped,
                attempts,
                exhausted: true,
            },
            app: app.map(str::to_owned),
        };
        divergence_text(&row, &Localizer::with_locale(locale)).replace(['\u{2068}', '\u{2069}'], "")
    };
    assert_eq!(
        sentence("en", 1, Some("xterm")),
        "Window 0x00000007 (xterm) is still on screen although Tessera minimized it. \
         Tessera gave up after 1 attempt."
    );
    assert_eq!(
        sentence("en", 2, None),
        "Window 0x00000007 is still on screen although Tessera minimized it. \
         Tessera gave up after 2 attempts."
    );
    assert_eq!(
        sentence("pt-BR", 1, Some("xterm")),
        "A janela 0x00000007 (xterm) continua na tela, embora o Tessera a tenha \
         minimizado. O Tessera desistiu após 1 tentativa."
    );
    assert_eq!(
        sentence("pt-BR", 2, None),
        "A janela 0x00000007 continua na tela, embora o Tessera a tenha minimizado. \
         O Tessera desistiu após 2 tentativas."
    );

    // Every divergence sentence takes the same arguments in every locale.
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for row in divergence_rows() {
            for attempts in [1, 2] {
                let mut row = row.clone();
                row.divergence.attempts = attempts;
                row.app = Some("xterm".into());
                let text = divergence_text(&row, &localizer);
                assert!(text.contains("(xterm)"), "{locale}: {text}");
                assert!(text.contains("0x00000"), "{locale}: {text}");
                assert!(!text.contains('{'), "{locale}: {text}");
                row.app = None;
                let text = divergence_text(&row, &localizer);
                assert!(!text.contains('('), "{locale}: {text}");
                assert!(!text.contains('{'), "{locale}: {text}");
            }
        }
    }
}
