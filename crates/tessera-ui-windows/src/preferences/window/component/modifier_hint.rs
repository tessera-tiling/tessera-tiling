// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::{ModifierNames, pages::recorder::modifier_hint};
use tessera_ui::toolkit::id::Surface;
use windows_reactor::{
    component,
    test::{ComponentHost, PropertyId, PropertyValue, RecordingAdapter},
};

#[test]
fn modifier_refusal_names_the_windows_key_in_every_language() {
    for locale in [
        "en", "de", "es", "fr", "it", "ja", "ko", "pt-BR", "ru", "zh-CN",
    ] {
        let localizer = Localizer::with_locale(locale);
        let model = PreferencesModel::new(&localizer);
        let reason = modifier_hint(ModifierNames::Win);
        let expected = reason.resolve(&localizer);
        assert!(expected.contains("Win"));
        let note = TreeNode::new(
            NodeId::root(Surface::Preferences).child("refusal"),
            NodeKind::Note,
        )
        .with_text(reason);
        let (channel, _owner) = OwnerChannel::detached();
        let input = WinUiInit::new(
            model,
            OpenWindows::Unsupported,
            channel,
            SectionId::Application,
        )
        .with_trees(vec![Tree::new(note).unwrap()]);
        let host = ComponentHost::mount(
            RecordingAdapter::new(),
            [component::<PreferencesWindow>("window", input)],
        );
        let graph = host.runtime().graph();
        assert!(
            graph.objects().any(|id| graph
                .properties(id)
                .unwrap_or_default()
                .iter()
                .any(|p| p.id == PropertyId::Text
                    && matches!(&p.value, PropertyValue::String(s) if s.as_ref() == expected))),
            "{locale}: {expected}"
        );
    }
}
