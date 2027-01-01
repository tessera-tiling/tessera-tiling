// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The Rules row summary is one readable sentence in every shipped language:
/// the readable application name with its condition and effect (parts), the
/// test verdict over an open window, and the counted texts (preview count,
/// moved position). Providers reproduce this sentence from the shared tree,
/// so one core proof covers them all.
#[test]
fn the_row_summary_is_a_readable_sentence_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let setup = Setup::default();
        let model = setup.model(&localizer);
        let windows = setup.windows.clone();
        let listed = Rc::new(move || OpenWindows::Listed(windows.clone()));
        let state = RulesState::new(model, Rc::clone(&localizer), listed, None);
        let rows = state.rows();
        let row = rows
            .iter()
            .find(|row| row.app == "org.mozilla.firefox")
            .expect("the Firefox assignment is listed");
        // Readable name: the name the system gives the application, not the id.
        let name = state.app_display_name(&row.app);
        assert_eq!(name, "Firefox", "{locale} loses the readable name");
        // Parts: the sentence carries the name, the condition and the effect.
        let sentence = state.row_sentence(row);
        assert!(!sentence.is_empty(), "{locale} has no row sentence");
        for part in [
            name.clone(),
            state.condition_label(&row.condition),
            state.effect_label(row.effect.clone()),
        ] {
            assert!(
                sentence.contains(part.as_str()),
                "{locale} sentence {sentence:?} lacks {part:?}"
            );
        }
        // The accessible name speaks of the same rule under its readable name.
        let label = state.row_label(row);
        assert!(
            label.contains(name.as_str()),
            "{locale} row name {label:?} loses the readable name"
        );
        // Verdict: testing the open window says what happens and why.
        let verdicts = state.verdict_parts(&firefox());
        assert!(!verdicts.is_empty(), "{locale} gives no verdict");
        for line in &verdicts {
            assert!(!line.what.is_empty(), "{locale} verdict says nothing");
            assert!(!line.why.is_empty(), "{locale} verdict says no reason");
        }
        // Counts: the preview count and the moved position name their number.
        let preview = state.preview_count_text(2);
        assert!(
            !preview.is_empty() && preview != "ui-rule-editor-preview-count",
            "{locale} has no preview count"
        );
        let moved = state.moved_message(row, 1).resolve(&localizer);
        assert!(
            moved.contains('2') && moved.contains(sentence.as_str()),
            "{locale} moved text {moved:?} loses the count or the rule"
        );
    }
}
