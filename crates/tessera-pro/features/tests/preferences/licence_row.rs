// SPDX-License-Identifier: Elastic-2.0
//! The form of the row that asks for a licence key: the label, the field with its button, the
//! texts, in every language and in every state without a licence.

use tessera_i18n::{Localizer, shipped_locales};
use tessera_pro::access::{FeatureAccess, ProStatus};
use tessera_pro::i18n::ids;
use tessera_pro::preferences::pro::{self, KeyDraft};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::toolkit::component::Live;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::{assert_eq, assert_ne};

#[path = "../common/licence_pages.rs"]
mod cases;
use cases::pages;

/// The field keeps its label. The retained-data text is one separate element after the field,
/// in the same order as the visual row, not repeated in its name or description.
#[test]
fn retained_data_is_one_separate_text_in_the_key_row() {
    tessera_pro::i18n::register();
    let page = pro::page_id(&NodeId::root(Surface::Preferences).child("content"));
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (state, tree) in pages(&localizer) {
            let field = tree.get(&pro::key_field_id(&page)).expect("the key field");
            let retained = tree
                .nodes()
                .find(|node| {
                    node.text
                        .as_ref()
                        .is_some_and(|text| text.id == ids::UI_PRO_DATA_RETAINED.as_str())
                })
                .expect("the retained-data text");
            let copy = page
                .child("license")
                .child("card")
                .keyed("row", "key")
                .child("copy");
            assert!(
                retained.id.is_child_of(&copy),
                "{locale} {state}: retained must be inside the licence row"
            );
            assert!(field.id.is_under(&copy));
            let name = field
                .accessible_name
                .as_ref()
                .expect("the field has a name")
                .resolve(&localizer);
            assert_eq!(
                name,
                tessera_i18n::ids::UI_PREFERENCES_LICENSE_KEY_LABEL.text(&localizer),
                "{locale}"
            );
            assert!(
                tessera_ui::toolkit::factory::described_text(&tree, field, &localizer).is_none()
            );
            assert_eq!(
                tree.nodes()
                    .filter(|node| node.text == retained.text)
                    .count(),
                1
            );
            let order = |id: &NodeId| tree.nodes().position(|node| node.id == *id).unwrap();
            assert!(order(&field.id) < order(&retained.id));
            if state == "waiting" {
                let waiting = tree
                    .get(&pro::waiting_id(&page))
                    .expect("waiting state has its note");
                assert_eq!(waiting.live, Some(Live::Polite));
                assert_eq!(
                    waiting.text.as_ref().expect("waiting text").id,
                    ids::UI_PRO_LICENSE_WAITING.as_str()
                );
                assert!(!field.enabled);
                assert!(!tree.get(&pro::activate_id(&page)).unwrap().enabled);
            }
            if state == "locked" {
                let reason = tree
                    .get(&pro::reason_id(&page))
                    .expect("locked store has its reason");
                let text = reason.text.as_ref().expect("reason text");
                assert_eq!(text.id, "error-seat-store-locked");
                assert_ne!(text.resolve(&localizer), text.id);
            }
        }
    }
}

/// A licensed page has no returning-user question and keeps the lease and seat actions.
#[test]
fn the_retained_data_text_still_shows_only_without_a_licence() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Licensed { holder: None })
            .with_valid_until(1_801_592_000),
    );
    let content = NodeId::root(Surface::Preferences).child("content");
    let tree = Tree::new(pro::page(&content, &model, &KeyDraft::default())).unwrap();
    let page = pro::page_id(&content);
    assert!(tree.get(&pro::lease_id(&page)).is_some());
    assert!(tree.get(&pro::deactivate_id(&page)).is_some());
    assert!(tree.nodes().all(|node| {
        node.text
            .as_ref()
            .is_none_or(|text| text.id != ids::UI_PRO_DATA_RETAINED.as_str())
    }));
}

/// The question and the full list of retained data use the approved wording, without changing
/// the accessible field label or adding a second note.
#[rstest::rstest]
#[case::en(
    "en",
    "Already have a Pro key?",
    "Did you use Pro on this computer before? Your sessions, profiles, custom layouts and presets are still stored, and they come back when you activate."
)]
#[case::pt_br(
    "pt-BR",
    "Já tem uma chave Pro?",
    "Já usou o Pro neste computador? Suas sessões, perfis, layouts personalizados e predefinições continuam guardados e voltam quando você ativar."
)]
#[case::de(
    "de",
    "Haben Sie bereits einen Pro-Schlüssel?",
    "Haben Sie Pro auf diesem Computer schon einmal verwendet? Ihre Sitzungen, Profile, eigenen Layouts und Layout-Vorlagen bleiben gespeichert und stehen nach der Aktivierung wieder zur Verfügung."
)]
#[case::es(
    "es",
    "¿Ya tienes una clave Pro?",
    "¿Ya has usado Pro en este equipo? Tus sesiones, perfiles, diseños personalizados y preajustes siguen guardados y vuelven a estar disponibles cuando lo activas."
)]
#[case::fr(
    "fr",
    "Vous avez déjà une clé Pro ?",
    "Avez-vous déjà utilisé Pro sur cet ordinateur ? Vos sessions, profils, dispositions personnalisées et préréglages sont toujours conservés et redeviennent disponibles à l’activation."
)]
#[case::it(
    "it",
    "Hai già una chiave Pro?",
    "Hai già usato Pro su questo computer? Le sessioni, i profili, i layout personalizzati e le preimpostazioni restano salvati e tornano disponibili quando lo attivi."
)]
#[case::ru(
    "ru",
    "У вас уже есть ключ Pro?",
    "Вы уже использовали Pro на этом компьютере? Ваши сеансы, профили, пользовательские раскладки и пресеты по-прежнему сохранены и снова станут доступны после активации."
)]
#[case::ja(
    "ja",
    "Pro キーをお持ちですか？",
    "このコンピューターで以前 Pro を使用していましたか？ セッション、プロファイル、カスタムレイアウト、プリセットは保存されたままで、アクティベートすると再び利用できます。"
)]
#[case::ko(
    "ko",
    "이미 Pro 키가 있나요?",
    "이 컴퓨터에서 Pro를 사용한 적이 있나요? 세션, 프로필, 사용자 지정 레이아웃과 프리셋은 계속 저장되어 있으며 활성화하면 다시 사용할 수 있습니다."
)]
#[case::zh_cn(
    "zh-CN",
    "已有 Pro 密钥？",
    "以前在这台电脑上用过 Pro 吗？您的会话、配置文件、自定义布局和预设仍然保留，激活后即可再次使用。"
)]
fn the_activation_question_and_retained_note_follow_the_prototype(
    #[case] locale: &str,
    #[case] label: &str,
    #[case] retained: &str,
) {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale(locale);
    let (_, tree) = pages(&localizer).into_iter().next().expect("the free page");
    let page = pro::page_id(&NodeId::root(Surface::Preferences).child("content"));
    let field = tree.get(&pro::key_field_id(&page)).expect("key field");
    assert_eq!(
        field.accessible_name.as_ref().unwrap().resolve(&localizer),
        label
    );
    for (message, expected) in [
        (tessera_i18n::ids::UI_PREFERENCES_LICENSE_KEY_LABEL, label),
        (ids::UI_PRO_DATA_RETAINED, retained),
    ] {
        let shown: Vec<_> = tree
            .nodes()
            .filter_map(|node| node.text.as_ref())
            .filter(|text| text.id == message.as_str())
            .map(|text| text.resolve(&localizer))
            .collect();
        assert_eq!(shown, [expected], "{locale}: {message:?}");
    }
}
