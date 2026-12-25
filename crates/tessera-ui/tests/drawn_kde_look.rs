// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn kde_primary_actions_have_the_approved_tint() {
    assert_eq!(
        DrawnValues::for_design(Design::Kde).primary_button_fill_alpha,
        0x4d
    );
}

#[test]
fn area_tags_have_a_pill_radius() {
    let drawn = DrawnValues::for_design(Design::Kde);
    assert_eq!(drawn.areas.tag.radius, 20);
    assert_eq!(drawn.areas.here.radius, 20);
}

/// The five KDE places keep a machine comparison: the `10-pro.agents` rows pin them in the
/// parity harness (`comparativo.json`), so none of them rots unseen. The comparison is read
/// from `TESSERA_COMPARATIVO` when the run carries no specs tree beside it (the copied source
/// of a host run), else from the specs tree beside the workspace.
#[test]
fn the_pro_agents_rows_pin_the_five_kde_places() {
    let text = std::env::var("TESSERA_COMPARATIVO").unwrap_or_else(|_| {
        let mut dir = std::env::current_dir().expect("a working directory");
        loop {
            let candidate =
                dir.join("specs/assets/prototype/capturas/kde/medidas/comparativo.json");
            if candidate.is_file() {
                break std::fs::read_to_string(candidate).expect("the comparison");
            }
            assert!(dir.pop(), "no specs tree beside the workspace");
        }
    });
    let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    for scheme in ["claro", "escuro"] {
        let items = value["itens"][scheme].as_array().expect("a list of items");
        for (id, want, unit) in [
            ("10-pro.agents.linha-de-recurso.altura", 72, "px"),
            ("10-pro.agents.botao-primario.tinta", 30, "%"),
            ("10-pro.agents.cartao-agentes.contorno", 1, "px"),
            ("10-pro.agents.etiqueta-modo-gratuito.contorno", 1, "px"),
            ("10-pro.agents.etiqueta-de-areas.raio", 20, "px"),
        ] {
            let entry = items.iter().find(|item| item["id"] == id).expect(id);
            assert_eq!(entry["prototipo"], want, "{id} prototype {scheme}");
            assert_eq!(entry["implementado"], want, "{id} implementation {scheme}");
            assert_eq!(entry["unidade"], unit, "{id} unit {scheme}");
        }
    }
}
